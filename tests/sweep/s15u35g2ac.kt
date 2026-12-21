class Box<T>(val v: T)

fun makeAdder(k: Int): (Int) -> Int = { it + k }

val prop: (Int) -> Int = { it + 1 }

fun takesList(l: List<String>): Int = l.size
fun takesPair(p: Pair<Int, String>): Int = p.first
fun takesMut(l: MutableList<String>): Int = l.size
fun takesMap(m: Map<String, Int>): Int = m.size
fun takesBox(b: Box<(Int) -> Int>): Int = b.v(1)
fun takesStrFn(f: (String) -> Unit): Int { f("x"); return 1 }
fun takesAnyFn(f: (Any) -> Any): Int = 1
fun takesTwo(f: (Int, String) -> Int): Int = f(1, "a")
fun takesNested(f: ((Int) -> Int) -> Int): Int = f { it }
fun takesNullable(f: ((Int) -> Int)?): Int = 1
fun takesFnList(l: List<(Int) -> Int>): Int = l.size
fun takesInt(x: Int): Int = x
fun takesStrNullable(s: String?): Int = 1
fun takesTwoFns(a: (Int) -> Int, b: (String) -> Int): Int = 1
fun retList(x: Int): List<String> = listOf()
fun retFn2(x: Int): (String) -> (Int) -> Int = { s -> { s.length + it } }
fun twice(f: (Int) -> Int): (Int) -> Int = { f(f(it)) }

fun main() {
    val r1 = ::takesList
    val r2 = ::takesPair
    val r3 = ::takesMut
    val r4 = ::takesMap
    val r5 = ::takesBox
    val r6 = ::takesStrFn
    val r7 = ::takesAnyFn
    val r8 = ::takesTwo
    val r9 = ::takesNested
    val r10 = ::takesNullable
    val r11 = ::takesFnList
    val r12 = ::takesInt
    val r13 = ::takesStrNullable
    val r14 = ::takesTwoFns
    val r15 = ::retList
    val r16 = ::retFn2
    val r17 = ::makeAdder
    val r18 = ::prop
    val k = ::twice
    println(k(makeAdder(2))(7))
    val lam1 = { f: (Int) -> Int -> f(1) }
    val lam2 = { x: Int -> makeAdder(x) }
    val lam3 = { f: List<(Int) -> Int> -> f.size }
    println(r1(listOf()) + r2(Pair(1, "a")) + r3(mutableListOf()) + r4(mapOf()))
    println(r5(Box({ x: Int -> x })) + r6({ }) + r7({ x: Any -> x }) + r8({ a, b -> a + b.length }))
    println(r9({ f -> f(1) }) + r10(null) + r11(listOf()) + r12(1) + r13(null) + r14({ x -> x }, { 1 }))
    println(r15(1).size + r16(1)("a")(2) + r17(2)(3) + r18()(1) + lam1(prop) + lam2(1)(1) + lam3(listOf()))
}
