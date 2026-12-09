class Big(val v: Int) {
    operator fun inc(): Big = Big(v + 1)
    operator fun dec(): Big = Big(v - 1)
    override fun toString() = "Big($v)"
}
fun s1(b0: Big): Big { var b = b0; ++b; return b }
fun s2(b0: Big): Big { var b = b0; b--; return b }
fun s3(b0: Big): Big { var b = b0; --b; return b }
fun s4(b0: Big): Big { var b = b0; b++; return b }
fun v1(b0: Big): Big { var b = b0; val c = b--; println(c); return b }
fun v2(b0: Big) { var b = b0; println(--b) }
fun v3(b0: Big) { var b = b0; println(b++); println(b) }
fun main() { val b = Big(1); println(s1(b)); println(s2(b)); println(s3(b)); println(s4(b)); println(v1(b)); v2(b); v3(b) }
