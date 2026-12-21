// A class member `by map` whose value type is a primitive other than `Int` and `Long`, or `Any`: a getter casts the
// value to `Number` (or its wrapper) and unboxes it, a `var`'s setter boxes it with the wrapper's `valueOf`
// (row 15r44a1a3b). A top-level `Map` delegate of such a type takes the same path.
class Kinds(m: Map<String, Any?>) {
    val flag: Boolean by m
    val c: Char by m
    val d: Double by m
    val f: Float by m
    val b: Byte by m
    val s: Short by m
    val o: Any by m
    val on: Any? by m
}

class Muts(m: MutableMap<String, Any?>) {
    var flag: Boolean by m
    var c: Char by m
    var d: Double by m
    var f: Float by m
    var b: Byte by m
    var s: Short by m
    var o: Any by m
    var on: Any? by m
}

val topMap: MutableMap<String, Any?> = mutableMapOf("tflag" to true, "tc" to 'q', "td" to 0.5, "topD" to 2.0)
var topFlag: Boolean by topMap
val topD: Double by topMap

fun main() {
    val k = Kinds(mapOf("flag" to true, "c" to 'x', "d" to 2.5, "f" to 1.5f, "b" to 3.toByte(), "s" to 4.toShort(), "o" to "obj", "on" to null))
    println("${k.flag} ${k.c} ${k.d} ${k.f} ${k.b} ${k.s} ${k.o} ${k.on}")
    val backing = mutableMapOf<String, Any?>("flag" to false, "c" to 'a', "d" to 1.0, "f" to 0.5f, "b" to 1.toByte(), "s" to 2.toShort(), "o" to 1, "on" to 2)
    val m = Muts(backing)
    m.flag = true
    m.c = 'z'
    m.d = m.d + 1.0
    m.f = 2.25f
    m.b = 5.toByte()
    m.s = 6.toShort()
    m.o = "x"
    m.on = null
    println("${m.flag} ${m.c} ${m.d} ${m.f} ${m.b} ${m.s} ${m.o} ${m.on} $backing")
    topFlag = false
    println("$topFlag $topD $topMap")
}
