fun pad(s: String): String = s.padStart(3)

fun padWith(s: String): String = s.padStart(4, '0')

fun main() {
    println(pad("7"))
    println(padWith("7"))
}
