import './styles.css';
import { mountHost } from './host';
import { mountJoin } from './join';
import { mountStage } from './stage';

const app = document.getElementById('app');
if (app) {
  const path = window.location.pathname;
  if (path.startsWith('/stage')) {
    mountStage(app);
  } else if (path.startsWith('/host')) {
    mountHost(app);
  } else {
    mountJoin(app);
  }
}
