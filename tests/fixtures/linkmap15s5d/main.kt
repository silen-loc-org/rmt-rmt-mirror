class Msg

class Uri(val value: String) {
    companion object {
        fun of(value: String) = Uri(value)
    }

    override fun toString() = value
}

class BiDiLens<IN : Any, FINAL>(val getFn: (IN) -> FINAL, val setFn: (FINAL, IN) -> IN)

class LensGet<IN, OUT>(val fn: (IN) -> OUT)

open class Spec<IN : Any, OUT>(
    val location: String,
    val get: LensGet<IN, OUT>,
    val setFn: (OUT, IN) -> IN
) {
    fun <NEXT> map(nextIn: (OUT) -> NEXT, nextOut: (NEXT) -> OUT) = mapWithNewMeta(nextIn, nextOut)

    fun <NEXT> mapWithNewMeta(nextIn: (OUT) -> NEXT, nextOut: (NEXT) -> OUT): Spec<IN, NEXT> =
        Spec(location, LensGet<IN, NEXT> { get.fn(it).let(nextIn) }, { next: NEXT, target: IN -> setFn(nextOut(next), target) })

    fun defaulted(name: String, default: OUT): BiDiLens<IN, OUT> =
        BiDiLens({ target: IN -> get.fn(target) }, { value: OUT, target: IN -> setFn(value, target) })

    fun defaulted(name: String, default: (IN) -> OUT): BiDiLens<IN, OUT> =
        BiDiLens({ target: IN -> default(target) }, { value: OUT, target: IN -> setFn(value, target) })
}

object Header : Spec<Msg, String>("header", LensGet { "" }, { _, target -> target }) {
    val LINK = map(
        {
            Regex("""<(.+?)>; rel="(.+?)"""")
                .findAll(it)
                .map {
                    it.destructured.match.groupValues[2] to
                        Uri.of(it.destructured.match.groupValues[1])
                }.toMap()
        },
        {
            it.map { """<${it.value}>; rel="${it.key}"""" }.joinToString(", ")
        }
    )
        .defaulted("Link", emptyMap())
}

fun main() {
    println(Header.LINK.getFn(Msg()))
}
