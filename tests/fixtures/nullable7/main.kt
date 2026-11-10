fun pick(name: String?): String {
    return name ?: "anon"
}

fun force(name: String?): String {
    return name!!
}

fun main() {
    println(pick(null))
    println(force("x"))
}
