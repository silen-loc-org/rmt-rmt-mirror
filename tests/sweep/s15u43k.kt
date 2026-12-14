// `for ((i, c) in s.withIndex())` over a String and a CharSequence: an index copy, then the character.
fun vowelsAt(s: String): String {
    val out = StringBuilder()
    for ((i, c) in s.withIndex()) {
        if (c in "aeiou") out.append(i).append(c)
    }
    return out.toString()
}

fun gaps(cs: CharSequence): List<Int> {
    val found = ArrayList<Int>()
    for ((i, c) in cs.withIndex()) {
        if (c == ' ') found.add(i)
    }
    return found
}

fun main() {
    println(vowelsAt("education"))
    println(gaps("a b  c"))
    var total = 0
    for ((_, c) in "xyz".withIndex()) total += c.code
    println(total)
    for ((i, c) in "hi".withIndex()) println("$i:$c")
}
