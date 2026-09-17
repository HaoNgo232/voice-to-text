import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles/minimalist.css';
import './styles/indicator.css';
import { IndicatorApp } from './components/indicator/IndicatorApp';

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <IndicatorApp />
  </React.StrictMode>
);
