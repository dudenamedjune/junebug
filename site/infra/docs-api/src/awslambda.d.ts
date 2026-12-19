import type { LambdaFunctionURLEvent } from "aws-lambda";
import type { Writable } from "node:stream";

type StreamifyHandler = (event: LambdaFunctionURLEvent, responseStream: Writable) => Promise<void>;

declare global {
  const awslambda: {
    readonly streamifyResponse: (handler: StreamifyHandler) => StreamifyHandler;
    readonly HttpResponseStream: {
      readonly from: (
        stream: Writable,
        metadata: { readonly statusCode: number; readonly headers: Readonly<Record<string, string>> },
      ) => Writable;
    };
  };
}

export {};
