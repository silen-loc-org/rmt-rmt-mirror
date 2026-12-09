fun withParam(a: IntArray): IntArray = intArrayOf(1, *a, 2)
fun withLocal(): IntArray { val a = intArrayOf(4, 5); return intArrayOf(1, *a, 2) }
fun single(): IntArray { val a = intArrayOf(4, 5); return intArrayOf(*a) }
fun computed(): IntArray = intArrayOf(1, *intArrayOf(4, 5))
fun singleLit(): IntArray = intArrayOf(*intArrayOf(4, 5))
fun paramSingle(a: IntArray): IntArray = intArrayOf(*a)
fun paramTail(a: IntArray): IntArray = intArrayOf(*a, 9)
fun twoLocals(): IntArray { val a = intArrayOf(4, 5); val b = intArrayOf(6); return intArrayOf(*a, *b) }
fun longMixed(l: LongArray): LongArray = longArrayOf(3L, *l)
fun longSingle(): LongArray { val l = longArrayOf(1L, 2L); return longArrayOf(*l) }
fun charMixed(c: CharArray): CharArray = charArrayOf('x', *c)
fun charSingle(): CharArray { val c = charArrayOf('a', 'b'); return charArrayOf(*c) }
fun doubleMixed(d: DoubleArray): DoubleArray = doubleArrayOf(0.5, *d)
fun floatSingle(): FloatArray { val f = floatArrayOf(1.5f); return floatArrayOf(*f) }
fun byteMixed(b: ByteArray): ByteArray = byteArrayOf(1, *b)
fun shortSingle(): ShortArray { val s = shortArrayOf(2, 3); return shortArrayOf(*s) }
fun flagMixed(z: BooleanArray): BooleanArray = booleanArrayOf(true, *z)

fun main() {
    println(withParam(intArrayOf(7)).contentToString())
    println(withLocal().contentToString())
    println(single().contentToString())
    println(computed().contentToString())
    println(singleLit().contentToString())
    println(paramSingle(intArrayOf(1, 2)).contentToString())
    println(paramTail(intArrayOf(1, 2)).contentToString())
    println(twoLocals().contentToString())
    println(longMixed(longArrayOf(4L)).contentToString())
    println(longSingle().contentToString())
    println(charMixed(charArrayOf('c')).concatToString())
    println(charSingle().concatToString())
    println(doubleMixed(doubleArrayOf(1.0)).contentToString())
    println(floatSingle().contentToString())
    println(byteMixed(byteArrayOf(5)).contentToString())
    println(shortSingle().contentToString())
    println(flagMixed(booleanArrayOf(false, true)).contentToString())
}
