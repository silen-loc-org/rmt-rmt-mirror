class C(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())
}

class D(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.length.toString())
}

fun g(xs: List<Int>, tag: String) = xs.size + tag.length
fun f1(z: String) = g(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())

fun main() {
    println(C("abc").xs.toString() + C("abc").tag)
    println(D("abc").xs.toString() + D("abc").tag)
    println(f1("abc"))
}
