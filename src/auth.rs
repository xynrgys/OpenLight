use yup_oauth2::authenticator_delegate::{DeviceFlowDelegate, DeviceAuthResponse};
use yup_oauth2::{ApplicationSecret};
use std::future::Future;
use std::pin::Pin;

pub struct KioskDeviceFlowDelegate {
    pub auth_url_sender: tokio::sync::watch::Sender<(String, String)>,
}

impl DeviceFlowDelegate for KioskDeviceFlowDelegate {
    fn present_user_code<'a>(
        &'a self,
        resp: &'a DeviceAuthResponse,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        let url = resp.verification_uri.clone();
        let code = resp.user_code.clone();
        let _ = self.auth_url_sender.send((url.clone(), code.clone()));

        Box::pin(async move {
            println!("Please visit {} and enter code {}", url, code);
        })
    }
}

pub async fn get_google_auth(
    secret: ApplicationSecret,
    auth_url_sender: tokio::sync::watch::Sender<(String, String)>
) -> Result<yup_oauth2::authenticator::Authenticator<hyper_rustls::HttpsConnector<hyper::client::HttpConnector>>, std::io::Error> {
    let auth = yup_oauth2::DeviceFlowAuthenticator::builder(secret)
        .flow_delegate(Box::new(KioskDeviceFlowDelegate { auth_url_sender }))
        .build()
        .await?;

    Ok(auth)
}
