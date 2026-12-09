// A `null` part of a string template is the text "null", and it folds with the neighbouring literals, also
// the literals of a nested template (kotlinc writes one `ldc` for the constant prefix).
fun main() {
    println("null=${null}")
    println("a${null}b")
    println("x=${null} n=${"in${3 * 2}ner"}")
    val i = 3
    println("null=${null} nested=${"in${i * 2}ner"}")
    println("a${"b${i}c"}d")
    println("a${"bc"}d${i}e")
}
