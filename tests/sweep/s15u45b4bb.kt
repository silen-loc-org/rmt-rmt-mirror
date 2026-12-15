// Inline calls in a function and in a later property getter: the SMAP lists the files in declaration order.
fun String.initials(): String = split(" ").filter { it.isNotEmpty() }.joinToString("") { it.take(1).uppercase() }

val String.vowelCount: Int get() = count { it in "aeiouAEIOU" }

fun String.words(): List<String> = split(" ").filter { it.isNotEmpty() }.map { it.lowercase() }

val String.consonants: Int get() = count { it.isLetter() && it !in "aeiouAEIOU" }

fun main() {
    println("ada lovelace grace hopper".initials())
    println("Programming Language".vowelCount)
    println("Hello World  Again".words())
    println("Hello World".consonants)
}
