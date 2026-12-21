class C(var n: Int) {
    operator fun inc(): C = C(n + 1)
    operator fun dec(): C = C(n - 1)
}

fun incLong(a: LongArray, i: Int) { a[i]++ }
fun incLongPre(a: LongArray, i: Int) { ++a[i] }
fun decLong(a: LongArray, i: Int) { a[i]-- }
fun addLong(a: LongArray, i: Int) { a[i] += 2 }
fun postLongValue(a: LongArray, i: Int): Long = a[i]++
fun prefixLongValue(a: LongArray, i: Int): Long = ++a[i]

fun incShort(a: ShortArray, i: Int) { a[i]++ }
fun postShortValue(a: ShortArray, i: Int): Short = a[i]++
fun incByte(a: ByteArray, i: Int) { a[i]++ }
fun postByteValue(a: ByteArray, i: Int): Byte = a[i]++
fun incChar(a: CharArray, i: Int) { a[i]++ }
fun postCharValue(a: CharArray, i: Int): Char = a[i]++
fun prefixCharValue(a: CharArray, i: Int): Char = ++a[i]

fun incDouble(a: DoubleArray, i: Int) { a[i]++ }
fun postDoubleValue(a: DoubleArray, i: Int): Double = a[i]++
fun prefixDoubleValue(a: DoubleArray, i: Int): Double = ++a[i]
fun decDouble(a: DoubleArray, i: Int) { a[i]-- }

fun incFloat(a: FloatArray, i: Int) { a[i]++ }
fun postFloatValue(a: FloatArray, i: Int): Float = a[i]++

fun incBoxedLong(a: Array<Long>, i: Int) { a[i]++ }
fun postBoxedLongValue(a: Array<Long>, i: Int): Long = a[i]++
fun incBoxedDouble(a: Array<Double>, i: Int) { a[i]++ }
fun postBoxedDoubleValue(a: Array<Double>, i: Int): Double = a[i]++

fun incUser(a: Array<C>, i: Int) { a[i]++ }
fun postUserValue(a: Array<C>, i: Int): C = a[i]++
fun prefixUserValue(a: Array<C>, i: Int): C = ++a[i]

fun idxExpr(a: LongArray, i: Int, j: Int) { a[i + j]++ }
fun idxExprPost(a: LongArray, i: Int, j: Int): Long = a[i + j]++

fun incBoxedFloat(a: Array<Float>, i: Int) { a[i]++ }
fun postBoxedShort(a: Array<Short>, i: Int): Short = a[i]++
fun prefixBoxedShort(a: Array<Short>, i: Int) { ++a[i] }
fun prefixBoxedChar(a: Array<Char>, i: Int): Char = ++a[i]
fun decBoxedByte(a: Array<Byte>, i: Int) { a[i]-- }

fun main() {
    val l = longArrayOf(1L, 2L, 3L)
    incLong(l, 0); incLongPre(l, 1); decLong(l, 2); addLong(l, 0)
    println(l.toList())
    println(postLongValue(l, 0)); println(prefixLongValue(l, 1))
    idxExpr(l, 0, 1); println(idxExprPost(l, 0, 1)); println(l.toList())
    val s = shortArrayOf(1); incShort(s, 0); println(postShortValue(s, 0)); println(s[0])
    val b = byteArrayOf(127); incByte(b, 0); println(postByteValue(b, 0)); println(b[0])
    val c = charArrayOf('a'); incChar(c, 0); println(postCharValue(c, 0)); println(prefixCharValue(c, 0)); println(c[0])
    val d = doubleArrayOf(1.5); incDouble(d, 0); println(postDoubleValue(d, 0)); println(prefixDoubleValue(d, 0)); decDouble(d, 0); println(d[0])
    val f = floatArrayOf(1.5f); incFloat(f, 0); println(postFloatValue(f, 0)); println(f[0])
    val bl: Array<Long> = arrayOf(5L); incBoxedLong(bl, 0); println(postBoxedLongValue(bl, 0)); println(bl[0])
    val bd: Array<Double> = arrayOf(5.0); incBoxedDouble(bd, 0); println(postBoxedDoubleValue(bd, 0)); println(bd[0])
    val u = arrayOf(C(1)); incUser(u, 0); println(postUserValue(u, 0).n); println(prefixUserValue(u, 0).n); println(u[0].n)
    val fs = arrayOf<Float>(1.5f); incBoxedFloat(fs, 0); println(fs[0])
    val ss = arrayOf<Short>(7); println(postBoxedShort(ss, 0)); prefixBoxedShort(ss, 0); println(ss[0])
    val cs = arrayOf<Char>('a'); println(prefixBoxedChar(cs, 0))
    val bs = arrayOf<Byte>(-128); decBoxedByte(bs, 0); println(bs[0])
}
