fun a(s: List<String>): List<String> = s.map(String::trim)

fun main() {
    println(a(listOf(" x ")))
}
