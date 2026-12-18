import { createDiscreteApi } from "naive-ui";

/** 脱离组件上下文的消息提示（供 store 使用） */
export const { message } = createDiscreteApi(["message"]);
