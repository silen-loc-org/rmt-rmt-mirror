import java.util.UUID

class Req(val tag: String)

class Lens<IN, OUT>(val name: String, val get: (IN) -> OUT) {
    operator fun invoke(target: IN): OUT = get(target)
}

open class Spec<IN, OUT>(val get: (IN) -> OUT) {
    fun <NEXT> map(nextIn: (OUT) -> NEXT) = Spec<IN, NEXT> { x: IN -> nextIn(get(x)) }

    fun required(name: String): Lens<IN, OUT> = Lens(name, get)
}

open class BiSpec<IN, OUT>(get: (IN) -> OUT, val set: (OUT) -> IN) : Spec<IN, OUT>(get) {
    fun <NEXT> map(nextIn: (OUT) -> NEXT, nextOut: (NEXT) -> OUT) = mapWith(nextIn, nextOut)

    private fun <NEXT> mapWith(nextIn: (OUT) -> NEXT, nextOut: (NEXT) -> OUT): BiSpec<IN, NEXT> =
        BiSpec({ x: IN -> nextIn(get(x)) }, { y: NEXT -> set(nextOut(y)) })
}

object Header : BiSpec<Req, String>({ it.tag }, { Req(it) })

val LENS = Header.map(UUID::fromString, UUID::toString).required("x")

fun main() {
    println(LENS(Req("8c4b2b68-7b1e-4f25-9b1e-000000000001")))
}
