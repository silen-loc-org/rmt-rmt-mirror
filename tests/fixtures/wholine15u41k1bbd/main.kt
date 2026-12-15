fun pick(x: Int): String = when (x) { 1 -> "a" 2 -> "b" else -> "c" }

fun range(x: Int): Int = when { x > 1 -> 10 else -> 20 }

fun kind(x: Any): Int = when (x) { is String -> 1 else -> 2 }

fun block(x: Int): Int = when (x) { 1 -> { 5 } else -> 6 }

fun iff(a: Boolean): Int = if (a) 1 else 2

fun show(x: Int) {
    when (x) { 1 -> println("one") else -> println("other") }
}

fun main() {
    println(pick(1) + pick(2) + pick(3))
    println(range(5) + range(0))
    println(kind("s") + kind(3))
    println(block(1) + block(2))
    println(iff(true) + iff(false))
    show(1)
    show(4)
}
