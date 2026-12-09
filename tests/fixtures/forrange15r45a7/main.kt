// `indices` of a `CharSequence` that is not a `String`: read through `CharSequence.length`, with no cast.
fun charSequenceIndices(cs: CharSequence): Int {
    var t = 0
    for (i in cs.indices) t += i
    return t
}

fun charSequenceReversed(cs: CharSequence) {
    for (i in cs.indices.reversed()) print(i)
    println()
}

fun builderIndices(sb: StringBuilder) {
    for (i in sb.indices) print(sb[i])
    println()
}

fun stringIndices(s: String) {
    for (i in s.indices) print(i)
    println()
}

fun main() {
    println(charSequenceIndices("abcd"))
    charSequenceReversed("xyz")
    builderIndices(StringBuilder("hey"))
    stringIndices("ab")
}
