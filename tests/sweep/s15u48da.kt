// Inline lambdas whose value is a call argument or a stored value, with the body ending in an inline call.
inline fun withLogger(log: (String) -> Unit, action: () -> String) {
    log("start")
    log(action())
}

inline fun show2(action: () -> String): String = action()

inline fun <T> measure(label: String, block: () -> T): T {
    val result = block()
    println("measured $label")
    return result
}

fun main() {
    withLogger({ println(it) }) { "abc".uppercase() }
    val s = show2 { "q".uppercase() }
    println(s)
    val total = measure("sum") { (1..100).sum() }
    println(total)
    val t = measure("up") { "mixed".lowercase() }
    println(t.length)
}
