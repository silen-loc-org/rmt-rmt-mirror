fun main() {
    val n = 5
    println(('a'..'z').none { it == 'c' })
    println(('a'..'e').all { it < 'z' })
    println(('a'..'c').any { it == 'b' })
    var k = 0
    ('a'..'d').forEach { k += it.code }
    println(k)
}
