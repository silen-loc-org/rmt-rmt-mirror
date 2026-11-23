class CT(val s: String) {
    fun header(): String = s
}

object Header {
    val LOCAL = CT::header
}

fun main() {
    println(1)
}
