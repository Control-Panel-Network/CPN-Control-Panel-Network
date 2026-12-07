use super::{runtime, test_state, with_test_data_dir};
use actix_web::{body::to_bytes, http::StatusCode, test::TestRequest};

#[test]
fn passkey_finish_and_totp_success_keep_the_same_safe_destination() {
    with_test_data_dir(|| {
        let state = test_state("completed");
        runtime().block_on(async {
            for (next, expected) in [
                (Some("/settings/version"), "/settings/version"),
                (Some("//outside.invalid"), "/dashboard"),
                (None, "/dashboard"),
            ] {
                let json = TestRequest::post()
                    .insert_header(("Accept", "application/json"))
                    .to_http_request();
                let finish = crate::panel_hub_routes_passkeys::json_session_ok(
                    &json,
                    &state,
                    "return-test",
                    next,
                );
                assert_eq!(finish.status(), StatusCode::OK);
                assert!(finish.headers().contains_key("set-cookie"));
                let body = to_bytes(finish.into_body()).await.unwrap();
                let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(value["redirect"], expected);
                assert_eq!(value["username"], "return-test");

                let form = TestRequest::post().to_http_request();
                let totp = crate::auth_api::login_success_response(
                    &form,
                    &state.token,
                    "return-test",
                    next,
                );
                assert_eq!(totp.status(), StatusCode::SEE_OTHER);
                assert_eq!(totp.headers().get("location").unwrap(), expected);
            }
        });
    });
}
