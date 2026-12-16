class C(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())
}

fun main() {
    println(C("abc").xs.toString() + C("abc").tag)
}
