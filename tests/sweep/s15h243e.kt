fun count(fs: List<(Int) -> Int>): Int = fs.size + fs[0](1)

fun fs(): List<(Int) -> Int> = listOf({ it + 1 })

fun pick(vararg fs: (Int) -> Int): (Int) -> Int = fs.last()

fun main() {
    println(count(listOf({ it + 1 }, { it * 10 })))
    val l: List<(Int) -> Int> = listOf({ it + 1 })
    println(l[0](2))
    val m: MutableList<(Int) -> Int> = mutableListOf({ it + 1 })
    val s: Set<(Int) -> Int> = setOf({ it + 2 })
    println(m[0](2) + s.first()(3))
    val a = mapOf("a" to { x: Int -> x })
    println(a["a"]!!(4))
    val mp: Map<String, (Int) -> Int> = mapOf("inc" to { it + 1 }, "dbl" to { it * 2 })
    println(mp["inc"]!!(5) + mp["dbl"]!!(5))
    println(fs()[0](6))
    println(pick({ it - 1 }, { it * 3 })(7))
    println(count(listOf({ x -> x + 100 })))
}
