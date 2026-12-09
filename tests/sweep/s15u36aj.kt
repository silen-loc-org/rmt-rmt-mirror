// `null` and nested templates: the constant parts of a template are one literal, and a nested template joins it.
fun main() {
    val i = 3
    println("null=${null}")
    println("a${null}b")
    println("x=${null} n=${"in${3 * 2}ner"}")
    println("null=${null} nested=${"in${i * 2}ner"}")
    println("a${"b${i}c"}d")
    println("a${"bc"}d${i}e")
    println("a${1}${i}")
    println("a${2.5}b$i")
}
