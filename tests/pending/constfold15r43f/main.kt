package p.q

const val LIMIT: Int = 7

fun show(): String = "limit=" + LIMIT

fun main() {
    println(show())
    println(LIMIT)
}
