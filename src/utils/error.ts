export function getErrorMessage(input: unknown) {
  if (typeof input === "string") {
    return input;
  }

  if (input instanceof Error) {
    return input.message;
  }

  return "发生未知错误";
}
