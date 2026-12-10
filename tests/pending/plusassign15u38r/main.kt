class Bag {
    val tags = mutableSetOf<String>()
}

fun main() {
    val s = mutableSetOf<String>()
    s += "a"
    val b = Bag()
    b.tags += "b"
    println(s)
    println(b.tags)
}
