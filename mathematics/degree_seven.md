## Degree seven: 17 rational preperiodic points

The degree-seven polynomial


```math
f(x)=x+\frac{(14/3-x)(x^2-1)(x^2-121)(x^2-144)}{201600}
```

or, in expanded form,

```math
f(x)=\frac{-3x^7+14x^6+798x^5-3724x^4-53067x^3+247646x^2+657072x-243936}{604800}
```
has 16 finite rational preperiodic points, and so 17 including the fixed point at infinity, beating the prior record by one.

![Degree-seven functional graph](../figures/septic17_001.svg)

### Method

There is an infinite family of symmetric ideal Prouhet–Tarry–Escott pairs of size six, arising from distinct representations of the same norm (see Hajdu and Tijdeman [1])

$$
a^2+ab+b^2=c^2+cd+d^2=N.
$$

The corresponding sets

$$
A=\{\pm a,\pm b,\pm(a+b)\},\qquad
B=\{\pm c,\pm d,\pm(c+d)\}
$$

have monic root polynomials $P_A,P_B$ differing by a constant $K=P_A-P_B$.

Applying the degree-raising construction (Proposition 2 from [manuscript](manuscript.pdf)) gives the family of degree-seven polynomials

$$
F_t(x)=x+(t-x)\frac{P_A(x)}{K}.
$$

By choosing parameters of the form

$$
t=u+\frac{K(s-u)}{P_A(u)},
\qquad s\in A\cup B,\quad u\notin A\cup B,
$$

we ensure that $F_t(u)=s$, giving at least 15 rational preperiodic points, including infinity, provided $t\notin A\cup B\cup\{u\}$. Further points can be obtained by searching for coincidences among these parameter values arising from distinct choices of $u$.

The smallest positive integer norm admitting two distinct unordered positive representations is $N=91$, giving the pair

$$
A=\{\pm5,\pm6,\pm11\},\qquad
B=\{\pm1,\pm9,\pm10\}.
$$

A search using this pair in both orientations yields two examples with 16 rational preperiodic points:

$$
g(x)=x-\frac{(-44/3-x)(x^2-25)(x^2-36)(x^2-121)}{100800}
$$

and

$$
h(x)=x+\frac{(119/8-x)(x^2-1)(x^2-81)(x^2-100)}{100800}.
$$

Extending the search to other integer norm classes produced an improvement at the very next eligible norm, $N=133$, with

$$
A=\{\pm1,\pm11,\pm12\},\qquad
B=\{\pm4,\pm9,\pm13\}.
$$

Taking $t=14/3$ gives the polynomial $f$ above.

In addition to the twelve points in the PTE pair, the fixed point $14/3$ and infinity, we obtain three further preperiodic points:

$$
-7\mapsto12,\qquad
-6\mapsto11,\qquad
3\mapsto4
$$

These are precisely the 17 rational preperiodic points of $f$.

Extending the bounded search to higher norm classes did not generate any further improvement. It isn't obvious to me whether the success of the two smallest norm classes, but no others, reflects some underlying arithmetic property or simply the limitations of the search.

### References

[1] L. Hajdu and R. Tijdeman, *The Diophantine equation
f(x)=g(y) for polynomials with simple rational roots*,
J. Lond. Math. Soc. **108** (2023), 309–339.
