fun a(c: Int): String = String(Character.toChars(c))

fun b(cs: CharArray): String = String(cs)

fun d(cs: CharArray): String {
    val s = String(cs)
    return s + s
}

fun main() {
    println(a(65) + b(charArrayOf('x')) + d(charArrayOf('y')))
}
