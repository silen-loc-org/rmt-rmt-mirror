fun grade(x: Int): String = when (x) { 1 -> "a" 2 -> "b" else -> "c" }

fun band(x: Int): Int = when { x > 1 -> 10 else -> 20 }

fun tag(x: Any): Int = when (x) { is String -> 1 else -> 2 }

fun twice(x: Int): Int = when (x) { 1 -> { x * 2 } else -> x + 6 }

fun pick(x: Int): Int = if (x > 0) 1 else 2

fun say(x: Int) {
    when (x) { 1 -> println("one") else -> println("other") }
    when (x) { 2 -> println("two"); else -> println("not two") }
}

fun many(x: Int) {
    when (x) { 1 -> println("one") 2 -> println("two") 3 -> println("three") else -> println("other") }
}

fun main() {
    many(1)
    many(3)
    many(9)
    println(grade(1) + grade(2) + grade(3))
    println(band(5) + band(0))
    println(tag("s") + tag(3))
    println(twice(1) + twice(4))
    println(pick(1) + pick(-1))
    say(1)
    say(2)
}
