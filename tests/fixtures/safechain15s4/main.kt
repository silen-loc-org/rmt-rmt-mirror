class W(val token: String, val contents: Map<String, String>) {
    companion object {
        fun parseHeader(headerValue: String): W {
            val parts = headerValue.split(" ", limit = 2)
            val token = parts[0]
            val contents = parts.getOrNull(1)?.split(",")
                ?.filter(String::isNotBlank)
                ?.associate {
                    val key = it.substringBefore("=").trim()
                    val value = it.substringAfter("=", "").trim().removeSurrounding("\"")
                    key to value
                } ?: emptyMap()
            return W(token.trim(), contents)
        }
    }
}

fun main() {
    println(W.parseHeader("Basic realm=\"x\"").contents)
}
