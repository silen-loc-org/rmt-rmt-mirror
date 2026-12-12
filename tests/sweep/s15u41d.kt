// Row 15u41d: `throw` of an elvis whose value is not a `Throwable`, run on the JVM. Each thrower is called and
// its exception's message printed; a thrower that returns normally prints `no throw`.
open class SErr(message: String) : Exception(message)

class SMiss(val p: String) : SErr("miss $p")

class SHold(val err: SErr?, val plain: Exception?)

fun thrownOf(block: () -> Unit): String =
    try {
        block()
        "no throw"
    } catch (e: Throwable) {
        e.javaClass.simpleName + ":" + e.message
    }

fun fromCatchVar(path: String, n: Int): String {
    var last: SMiss? = null
    for (i in 1..n) {
        try {
            if (i > 0) return path + i
        } catch (e: SMiss) {
            last = e
        }
    }
    throw last ?: IllegalStateException("none $n")
}

fun fromProperty(h: SHold): Nothing = throw h.err ?: IllegalArgumentException("prop")

fun fromPlain(h: SHold): Nothing = throw h.plain ?: IllegalArgumentException("plain")

fun fromChain(a: SErr?, b: Exception?): Nothing = throw (a ?: b) ?: IllegalStateException("chain")

fun fromRightChain(a: SErr?, b: Exception?): Nothing = throw a ?: b ?: IllegalStateException("right")

fun fromWhen(k: Int, last: SErr?): Nothing {
    when (k) {
        1 -> throw last ?: IllegalStateException("w1")
        else -> throw last ?: IllegalStateException("w2")
    }
}

fun fromIf(k: Int, a: Exception?): Int {
    if (k > 0) throw a ?: IllegalStateException("i$k")
    return k
}

fun main() {
    println(thrownOf { fromCatchVar("p", 2) })
    println(thrownOf { fromCatchVar("p", 0) })
    println(thrownOf { fromProperty(SHold(null, null)) })
    println(thrownOf { fromProperty(SHold(SMiss("m"), null)) })
    println(thrownOf { fromPlain(SHold(null, RuntimeException("x"))) })
    println(thrownOf { fromPlain(SHold(null, null)) })
    println(thrownOf { fromChain(null, null) })
    println(thrownOf { fromChain(SMiss("c"), null) })
    println(thrownOf { fromChain(null, RuntimeException("d")) })
    println(thrownOf { fromRightChain(null, null) })
    println(thrownOf { fromRightChain(null, RuntimeException("e")) })
    println(thrownOf { fromWhen(1, null) })
    println(thrownOf { fromWhen(2, SMiss("w")) })
    println(thrownOf { fromIf(1, null) })
    println(thrownOf { println(fromIf(0, null)) })
}
