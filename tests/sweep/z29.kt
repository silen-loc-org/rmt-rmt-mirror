// Char ranges and arithmetic: a Caesar shift with `'a' + Int`, `Char - Char`, step over a range, Char += Int,
// Char(Int), Char.code, filtering a range by membership in a String.
fun caesar(s: String, k: Int): String {
    val sb = StringBuilder()
    for (c in s) {
        sb.append(
            when (c) {
                in 'a'..'z' -> 'a' + (c - 'a' + k + 26) % 26
                in 'A'..'Z' -> 'A' + (c - 'A' + k + 26) % 26
                else -> c
            }
        )
    }
    return sb.toString()
}

fun main() {
    println(caesar("Hello, World!", 3))
    println(caesar(caesar("abcxyz", 5), -5))
    val letters = ('a'..'e').toList()
    println(letters)
    println(('a'..'e').step(2).toList())
    println('z' - 'a')
    println('a' + 1)
    println(('a' + 1).code)
    println('x'.code.toChar())
    println(('A'..'Z').count { it in "AEIOU" })
    var c = 'm'
    c++
    c += 2
    println(c)
    println(c.uppercaseChar().isUpperCase())
    println(maxOf('p', 'b'))
    println('d' in 'a'..'c')
    println(('0'..'9').map { it - '0' }.sum())
    println(Char(65) + "B")
    println('A'.lowercase())
    println(listOf('q', 'a').sorted())
    println(('a'..'z').filter { it in "rmt" }.joinToString(""))
}
