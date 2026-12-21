fun main() {
    val gen = sequence {
        yield("a")
        yield("b")
    }
    println(gen.toList() + gen.toList())
}
