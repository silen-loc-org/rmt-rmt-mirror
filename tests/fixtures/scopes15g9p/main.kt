data class W(val fields: Map<String, List<String>>, val errors: List<String> = emptyList()) {
    operator fun minus(name: String): W = copy(fields = fields.filterKeys { it != name })
    fun only(name: String): Map<String, List<String>> = fields.filterKeys { it != name }
}

class Handler(val prefix: String) {
    fun handle(path: String): String = path + prefix
}

class Matcher(val handler: Handler, val prefix: String) {
    fun match(): () -> String = handler.handle("x").let {
            when {
                it.length > 3 -> { -> it }
                prefix.isNotEmpty() ->
                    handler.handle(prefix).let {
                        when {
                            it.length > 2 -> { -> it }
                            else -> { -> "none" }
                        }
                    }
                else -> { -> "else" }
            }
        }
}

fun main() {
    println(W(mapOf("a" to listOf("b")), emptyList()).minus("a"))
    println(W(mapOf("a" to listOf("b"))).only("b"))
    println(Matcher(Handler("ab"), "c").match()())
}
