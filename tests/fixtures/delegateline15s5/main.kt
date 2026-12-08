object Header {
    fun spec(name: String, n: Int) = name + n
}

val Header.FIRST by lazyOf(
    Header.spec(
        "a",
        1
    )
)

val Header.SECOND by lazyOf(Header.spec("b", 2))

fun main() {
    println(Header.FIRST)
    println(Header.SECOND)
}
