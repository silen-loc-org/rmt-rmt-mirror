class Failure(val metas: List<String>, cause: Exception?, val target: Any?, message: String) : RuntimeException(message, cause)

class Spec(val metas: List<String>) {
    fun lens(get: (String) -> List<String>): (String) -> String = { target ->
        try {
            get(target)
        } catch (e: Exception) {
            throw if (e is Failure) e else Failure(metas.map { "invalid $it" }, e, target, e.message ?: "<unknown>")
        }.let { if (it.isEmpty()) throw Failure(metas.map { "missing $it" }, null, target, "x") else it.first() }
    }
}

fun main() {
    println(Spec(listOf("a")).lens { listOf(it) }("t"))
}
