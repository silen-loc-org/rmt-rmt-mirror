class Failure(val metas: List<Any>, cause: Exception? = null, val target: Any? = null, message: String = "m") : RuntimeException(message, cause)

class Invalid(val meta: String)

class Missing(val meta: String)

class Holder<OUT>(val metas: List<String>, val get: (String) -> OUT, val set: (OUT, String) -> String)

open class Spec<OUT>(val metas: List<String>, private val get: (String) -> List<OUT>) {
    fun <NEXT> map(next: (OUT) -> NEXT): List<NEXT> = listOf()

    fun lens(): Holder<OUT> {
        val getLens = get
        return Holder(metas, { target ->
            try {
                getLens(target)
            } catch (e: Exception) {
                throw if (e is Failure) e else Failure(metas.map(::Invalid), e, target, e.message ?: "<unknown>")
            }.let { if (it.isEmpty()) throw Failure(metas.map(::Missing), target = target) else it.first() }
        },
            { out: OUT, target: String -> "$out$target" }
        )
    }
}

fun main() {
    println(Spec(listOf("a")) { listOf(it) }.lens().get("t"))
}
