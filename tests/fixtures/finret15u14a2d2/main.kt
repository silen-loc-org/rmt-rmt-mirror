fun f(): Int {
    try { println(1) } catch (e: Exception) { println(e.message) } finally { return 2 }
}

fun g(): Int {
    try { println(3) } finally { return 4 }
}

fun main() {
    println(f())
    println(g())
}
