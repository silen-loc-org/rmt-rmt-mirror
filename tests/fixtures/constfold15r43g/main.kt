package p.q

const val LIMIT: Int = 7
const val NAME: String = "name"
const val A: Int = 3
const val B: Int = A + 1
const val BIG: Long = 1234567890123L
const val CH: Char = 'c'
const val FLAG: Boolean = true
const val DBL: Double = 1.5
const val BIGD: Double = 1.0E10
const val FL: Float = 2.5f

object Config {
    const val TAG: String = "cfg"
    const val SIZE: Int = 9
}

class Holder {
    companion object {
        const val KEY: String = "key"
        const val COUNT: Int = 5
    }
}

fun dollar(): String = "$LIMIT"
fun wrapped(): String = "a${LIMIT}b"
fun concatName(): String = "x" + NAME
fun constOfConst(): String = "v=" + B
fun longT(): String = "big=$BIG"
fun charT(): String = "ch=$CH"
fun boolT(): String = "flag=$FLAG"
fun objT(): String = "obj=${Config.TAG}:${Config.SIZE}"
fun compT(): String = "comp=" + Holder.KEY + Holder.COUNT
fun litInt(): String = "n=" + 7
fun sumT(): String = "sum=" + (B + 1)
fun dblT(): String = "d=" + DBL
fun bigT(): String = "e=$BIGD"
fun floatT(): String = "f=" + FL

fun main() {
    println(dollar())
    println(wrapped())
    println(concatName())
    println(constOfConst())
    println(longT())
    println(charT())
    println(boolT())
    println(objT())
    println(compT())
    println(litInt())
    println(sumT())
    println(dblT())
    println(bigT())
    println(floatT())
}
