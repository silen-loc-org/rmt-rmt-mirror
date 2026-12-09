// String templates with every primitive kind as an expression, a $ followed by a name, ${} around arithmetic that
// mixes types, templates nested in templates, Unit and null in a template, unsigned values in a template.
fun main() {
    val i: Int = -42
    val l: Long = 1L shl 35
    val d: Double = 2.50
    val f: Float = 0.1f
    val c: Char = 'Z'
    val b: Byte = -3
    val s: Short = 1234
    val z: Boolean = i < 0
    println("i=$i l=$l d=$d f=$f c=$c b=$b s=$s z=$z")
    println("sum=${i + 1} prod=${l * 2} div=${d / 4} ch=${c + 1} bit=${i and 0xF}")
    println("$i$i ${i}$c $c$c")
    println("neg=${-l} ${i.toLong() - l} ${f * 3} ${b * s}")
    println("cmp=${l > i} ${c.code} ${c.isLetter()} ${z.not()}")
    val u: UInt = 7u
    val ul: ULong = 9uL
    println("u=$u ul=$ul ${u * 2u}")
    println("unit=${Unit} null=${null} nested=${"in${i * 2}ner"}")
    val arr = intArrayOf(1, 2)
    println("arr=${arr.size} first=${arr[0] + 0.5}")
    println("1e${2}=${1e2} ${1.0f / 4} ${100L / 3}")
    val nums = listOf(1, 2, 3)
    println("list=$nums count=${nums.count { it > i }} last=${nums.last() * d}")
    println("${if (z) "neg" else "pos"} ${when (c) { 'Z' -> 'z'; else -> '?' }}")
    println("$$i \$l ${'$'}")
    println("${s.toByte()} ${b.toInt().toChar().code} ${l.toFloat()} ${(i shl 2).toShort()}")
}
