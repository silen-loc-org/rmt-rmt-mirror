inline fun <T> measure(label: String, block: () -> T): T {
    val result = block()
    println("measured $label")
    return result
}

inline fun withLogger(log: (String) -> Unit, action: () -> String) {
    log("start")
    log(action())
}

inline fun show(action: () -> String) {
    println(action())
}

fun main() {
    val total = measure("sum") { (1..100).sum() }
    println(total)
    withLogger({ println(it) }) { "abc".uppercase() }
    show { "xyz".lowercase() }
    val s = show2 { "q".uppercase() }
    println(s)
}

inline fun show2(action: () -> String): String = action()
