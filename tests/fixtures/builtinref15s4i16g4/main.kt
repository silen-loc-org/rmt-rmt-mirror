fun viaVal(): Int {
    val h: (Int, Int) -> Int = Int::plus
    return h(1, 2)
}

fun viaTimes(): Int {
    val h: (Int, Int) -> Int = Int::times
    return h(3, 4)
}

fun viaCompare(): Int {
    val h: (Int, Int) -> Int = Int::compareTo
    return h(3, 4)
}

fun viaStr(): String {
    val s: (String, Any?) -> String = String::plus
    val x: Any? = 1
    return s("a", x)
}

fun main() {
    println(viaVal())
    println(viaTimes())
    println(viaCompare())
    println(viaStr())
}
