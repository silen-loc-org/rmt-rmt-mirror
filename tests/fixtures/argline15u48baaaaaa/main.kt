class V1(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())
}
class V2(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>(), z.uppercase())
}
class V3(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, "x" + z)
}
class V4(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.length.toString())
}
class V5(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.trim())
}
class V6(val xs: List<Int>, val tag: String) {
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.lowercase().trim())
}
fun g(xs: List<Int>, tag: String) = xs.size + tag.length
fun f1(z: String) = g(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())
fun f2(z: String) = g(mutableListOf<Int>().apply { add(z.length) }, z.uppercase()).toString() + z.uppercase()
fun main() {
    println(V1("a").tag + V2("a").tag + V3("a").tag + V4("a").tag + V5("a").tag + V6("a").tag + f1("a") + f2("a"))
}
