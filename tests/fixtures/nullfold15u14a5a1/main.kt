fun literalLength() {
    val t: String? = "abc"
    println(t?.length)
}

fun nullLength() {
    val s: String? = null
    println(s?.length)
}

fun elvisLength() {
    val t: String? = "abc"
    println(t?.length ?: -1)
}

fun nullElvis() {
    val s: String? = null
    println(s?.length ?: 7)
}

fun main() {
    literalLength()
    nullLength()
    elvisLength()
    nullElvis()
}
