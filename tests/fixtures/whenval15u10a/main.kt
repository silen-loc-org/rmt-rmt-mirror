// `when` over a local `val` with a constant value, with a range branch. Measured: byte-identical (row 15u10a, sweep `s32`).
fun main() {
    val x = 3
    val s = when (x) {
        in 3..5 -> "mid"
        else -> "other"
    }
    println(s)
}
