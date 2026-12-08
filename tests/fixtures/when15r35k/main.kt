fun kind(name: String): Int = when (name) {
    "Aa", "x" -> 1
    "BB" -> 2
    "content-type", "x" -> 3
    "zz" -> 4
    else -> 0
}

fun letter(s: String): String = when (s) {
    "a" -> "first"
    "b", "c" -> "second"
    "d" -> "third"
    else -> "other"
}

fun log(s: String) {
    when (s) {
        "one" -> println(1)
        "two" -> println(2)
        "three" -> println(3)
    }
}

fun main() {
    println(kind("BB"))
    println(letter("c"))
    log("two")
}
