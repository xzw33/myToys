export interface ApiError {
  code: string;
  message: string;
  detail?: string | null;
}
