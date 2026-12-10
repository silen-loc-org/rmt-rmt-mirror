fun f(x: Any, s: StringBuilder, l: MutableList<Int>) {
    for (k in 0..1) {
        when (x) {
            is String -> l.add(1)
            is Int -> s.append('c')
            else -> break
        }
    }
}

fun g(x: Any, s: StringBuilder, l: MutableList<Int>) {
    when (x) {
        is String -> l.add(1)
        is Int -> s.append('c')
        else -> return
    }
}

fun h(x: Any, s: StringBuilder, l: MutableList<Int>) {
    when (x) {
        is String -> l.add(1)
        is Int -> s.append('c')
        else -> println(x)
    }
}

fun main() {
    f("a", StringBuilder(), mutableListOf())
    g(1, StringBuilder(), mutableListOf())
    h(2.0, StringBuilder(), mutableListOf())
}
