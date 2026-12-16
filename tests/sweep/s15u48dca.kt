// map with a non-local return, then a constructor call whose arguments are spilled around an inlined
// getOrElse: the top-level spills start above the map's kept destination slot. The map body returns
// from the function (`?: return null`), which is what keeps its slot.
class V(val a: Int, val b: Int, val c: Int)

fun parse(text: String): V? {
    val parts = text.split('.')
    if (parts.size !in 2..3) return null
    val nums = parts.map { it.toIntOrNull() ?: return null }
    return V(nums[0], nums[1], nums.getOrElse(2) { 0 })
}

fun main() {
    println(parse("1.2")?.c)
    println(parse("3.4.5")?.c)
    println(parse("x.1") == null)
    println(parse("7.8.9")?.a)
}
