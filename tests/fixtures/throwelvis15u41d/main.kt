// `throw` of an elvis whose value is not a `Throwable`: each side is cast to `Throwable` and the chain ends in one `athrow`.
// Row 15u41d. Shapes: a `Throwable?` left (ifnonnull), an `Exception?` left (dup; ifnull; checkcast), a property,
// a call, a catch variable with a try loop (the checkcast stays), a chain of three, a `when` branch and an `if`.
open class PE(message: String) : Exception(message)

class PS(val p: String) : PE("s $p")

class Holder(val err: Throwable?, val other: Exception?)

fun pickThrowable(a: Throwable?): Nothing = throw a ?: IllegalStateException("t")

fun pickException(a: Exception?): Nothing = throw a ?: RuntimeException("e")

fun pickProperty(h: Holder): Nothing = throw h.other ?: IllegalStateException("p")

fun pickThrowableProperty(h: Holder): Nothing = throw h.err ?: IllegalStateException("q")

fun find(): IllegalArgumentException? = null

fun mk(): Throwable = IllegalStateException("m")

fun pickCall(): Nothing = throw find() ?: IllegalStateException("c")

fun pickCallThrowable(a: Exception?): Nothing = throw a ?: mk()

fun pickRight(a: Throwable?, t: Throwable): Nothing = throw a ?: t

fun pickChain(a: Throwable?, b: Exception?): Nothing = throw a ?: b ?: IllegalStateException("chain")

fun pickChainLeft(a: Exception?, b: Exception?): Nothing = throw (a ?: b) ?: IllegalStateException("left")

fun pickWhen(k: Int, last: PE?): Nothing {
    when (k) {
        1 -> throw last ?: IllegalStateException("w1")
        else -> throw last ?: IllegalStateException("w2")
    }
}

fun pickIf(k: Int, a: Exception?): Int {
    if (k > 0) throw a ?: IllegalStateException("i" + k)
    return k
}

fun retry(path: String, attempts: Int): String {
    var last: PS? = null
    for (i in 1..attempts) {
        try {
            return path + i
        } catch (e: PS) {
            last = e
        }
    }
    throw last ?: IllegalStateException("no attempts")
}

fun main() {
    val tries = listOf<() -> Unit>(
        { pickThrowable(null) },
        { pickException(null) },
        { pickProperty(Holder(null, null)) },
        { pickThrowableProperty(Holder(null, null)) },
        { pickCall() },
        { pickCallThrowable(null) },
        { pickRight(null, RuntimeException("r")) },
        { pickChain(null, null) },
        { pickChainLeft(null, null) },
        { pickWhen(1, null) },
        { pickIf(1, null) },
    )
    for (t in tries) {
        try {
            t()
        } catch (e: Exception) {
            println(e.message)
        }
    }
    println(retry("x", 2))
}
