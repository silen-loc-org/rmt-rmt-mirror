fun main() {
    val it2 = iterator {
        yield("a")
        yield("b")
    }
    println(it2.next() + " " + it2.next())
}
