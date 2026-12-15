fun classify(s: String): Int {
    var r = 0
    if (s == "aa" || s == "bb") r = 1 else if (s == "cc") r = 2 else r = 3
    return r
}

fun main() {
    println(classify("aa"))
    println(classify("bb"))
    println(classify("cc"))
    println(classify("zz"))
}
