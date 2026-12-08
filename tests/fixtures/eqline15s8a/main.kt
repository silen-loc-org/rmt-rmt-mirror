fun a(name: String, other: String): Boolean {
    return name == other
        .trim()
}

fun main() {
    println(a("x", " x "))
}
