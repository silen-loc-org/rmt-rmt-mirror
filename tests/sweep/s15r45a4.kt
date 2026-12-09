fun one(n: Int): Int { var t = 0; for (i in 0 until n step 1) t += i; return t }
fun oneContinue(n: Int) { for (i in 0 until n step 1) { if (i == 2) continue; print(i) }; println() }
fun charStep() { for (c in 'a' until 'k' step 3) print(c); println() }
fun charContinue() { for (c in 'a' until 'e' step 1) { if (c == 'b') continue; print(c) }; println() }
fun longStep(n: Long) { for (x in 0L until n step 2) print(x); println() }
fun longStepOne(n: Long) { var t = 0L; for (x in 5L until n step 4) t += x; println(t) }
fun main() { println(one(5)); oneContinue(4); charStep(); charContinue(); longStep(7L); longStepOne(20L) }
